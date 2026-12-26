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
	Filter    json.RawMessage `json:"filter"`
	Since     *string         `json:"since"`
	TimeoutMS int64           `json:"timeout_ms"`
}

func (r syncRoom) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	address := c.BuildURLWithFullQuery(mautrix.ClientURLPath{"v3", "sync"}, func(q url.Values) {
		q.Set("filter", string(r.Filter))
		q.Set("timeout", strconv.FormatInt(r.TimeoutMS, 10))
		if r.Since != nil {
			q.Set("since", *r.Since)
		}
	})
	return readJSON(ctx, c, address, object)
}

type getEvent struct {
	authenticated
	RoomID  id.RoomID  `json:"room_id"`
	EventID id.EventID `json:"event_id"`
}

func (r getEvent) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	return readJSON(ctx, c, c.BuildClientURL("v3", "rooms", r.RoomID, "event", r.EventID), object)
}
