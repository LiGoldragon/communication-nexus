package main

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/url"
	"strconv"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/id"
)

// The translator interprets these replies. In particular room state must
// remain an array: indexing events would hide duplicate state keys.
type jsonShape byte

const (
	object jsonShape = '{'
	array  jsonShape = '['
)

func readJSON(ctx context.Context, c *mautrix.Client, address string, shape jsonShape) (any, error) {
	data, err := c.MakeRequest(ctx, http.MethodGet, address, nil, nil)
	if err != nil {
		return nil, err
	}
	data = bytes.TrimSpace(data)
	var read any
	if len(data) == 0 || data[0] != byte(shape) || json.Unmarshal(data, &read) != nil {
		return nil, badAnswer("unexpected homeserver JSON shape")
	}
	return read, nil
}

type state struct {
	authenticated
	RoomID id.RoomID `json:"room_id"`
}

func (r state) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	return readJSON(ctx, c, c.BuildClientURL("v3", "rooms", r.RoomID, "state"), array)
}

type syncRoom struct {
	authenticated
	Filter       json.RawMessage `json:"filter"`
	Since        *string         `json:"since"`
	TimeoutMS    int64           `json:"timeout_ms"`
	limit, pages int
}

func (r syncRoom) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	var filter map[string]any
	if err := json.Unmarshal(r.Filter, &filter); err != nil {
		return nil, badAnswer("invalid sync filter")
	}
	room, _ := filter["room"].(map[string]any)
	rooms, _ := room["rooms"].([]any)
	timelineFilter, _ := room["timeline"].(map[string]any)
	if len(rooms) != 1 || timelineFilter == nil {
		return nil, badAnswer("sync requires one room and a timeline filter")
	}
	roomID, _ := rooms[0].(string)
	if roomID == "" {
		return nil, badAnswer("sync filter has no room ID")
	}
	timelineFilter["limit"] = r.limit
	filterJSON, err := json.Marshal(filter)
	if err != nil {
		return nil, err
	}
	address := c.BuildURLWithFullQuery(mautrix.ClientURLPath{"v3", "sync"}, func(q url.Values) {
		q.Set("filter", string(filterJSON))
		q.Set("timeout", strconv.FormatInt(r.TimeoutMS, 10))
		if r.Since != nil {
			q.Set("since", *r.Since)
		}
	})
	response, err := readJSON(ctx, c, address, object)
	if err != nil || r.Since == nil {
		return response, err
	}

	// A first listen has no lower boundary; only an incremental listen can
	// close the hole between its since and the room's prev_batch.
	allRooms, _ := response.(map[string]any)["rooms"].(map[string]any)
	joined, _ := allRooms["join"].(map[string]any)
	current, _ := joined[roomID].(map[string]any)
	timeline, _ := current["timeline"].(map[string]any)
	if timeline["limited"] != true {
		return response, nil
	}
	if err := r.closeGap(ctx, c, id.RoomID(roomID), timelineFilter, timeline); err != nil {
		return nil, err
	}
	return response, nil
}

type getEvent struct {
	authenticated
	RoomID  id.RoomID  `json:"room_id"`
	EventID id.EventID `json:"event_id"`
}

func (r getEvent) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	return readJSON(ctx, c, c.BuildClientURL("v3", "rooms", r.RoomID, "event", r.EventID), object)
}
