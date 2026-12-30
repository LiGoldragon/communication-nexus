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

// The caller supplies runtime defaults; the command's older explicit
// --sync-limit may still override the requested count.
type intakeLimits struct {
	Limit int `json:"sync_limit"`
	Bytes int `json:"part_bytes"`
	Wire  int `json:"wire_bytes"`
}

func (r intakeLimits) limited(override int) intakeLimits {
	if override > 0 {
		r.Limit = override
	}
	return r
}

// Tokens are opaque. Never cut an HTTP page in the middle and pretend to
// have consumed its end token. Ask Matrix for fewer events at the same
// starting position until the projected answer fits. One indivisible
// event may use the transport headroom, but cannot exceed the wire bound.
func (r intakeLimits) bounded(fetch func(int, bool) (any, error)) (any, error) {
	if r.Limit <= 0 || r.Bytes <= 0 || r.Bytes > r.Wire {
		return nil, badAnswer("intake requires a positive event limit and a bounded part size")
	}
	for limit, first := r.Limit, true; ; limit, first = max(1, limit/2), false {
		part, err := fetch(limit, first)
		if err != nil {
			return nil, err
		}
		encoded, err := json.Marshal(answer{Answered: part})
		if err != nil {
			return nil, err
		}
		if len(encoded) < r.Bytes || (limit == 1 && len(encoded) < r.Wire) {
			return part, nil
		}
		if limit == 1 {
			return nil, badAnswer("one Matrix event exceeds the intake wire bound")
		}
	}
}

type syncRoom struct {
	authenticated
	Filter    json.RawMessage `json:"filter"`
	Since     *string         `json:"since"`
	TimeoutMS int64           `json:"timeout_ms"`
	intakeLimits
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
	return r.intakeLimits.bounded(func(limit int, first bool) (any, error) {
		timelineFilter["limit"] = limit
		filterJSON, err := json.Marshal(filter)
		if err != nil {
			return nil, err
		}
		address := c.BuildURLWithFullQuery(mautrix.ClientURLPath{"v3", "sync"}, func(q url.Values) {
			q.Set("filter", string(filterJSON))
			if first {
				q.Set("timeout", strconv.FormatInt(r.TimeoutMS, 10))
			} else {
				q.Set("timeout", "0") // refetch at the same position without another long poll
			}
			if r.Since != nil {
				q.Set("since", *r.Since)
			}
		})
		response, err := readJSON(ctx, c, address, object)
		if err != nil {
			return nil, err
		}
		raw := response.(map[string]any)
		result := selectFields(raw, "next_batch")
		allRooms, _ := raw["rooms"].(map[string]any)
		joined, _ := allRooms["join"].(map[string]any)
		current, _ := joined[roomID].(map[string]any)
		timeline, _ := current["timeline"].(map[string]any)
		if timeline != nil {
			tail := selectFields(timeline, "limited", "prev_batch")
			if events, ok := timeline["events"].([]any); ok {
				tail["events"] = wordsOnly(events)
			}
			result["rooms"] = map[string]any{
				"join": map[string]any{roomID: map[string]any{"timeline": tail}},
			}
		}
		return result, nil
	})
}

type getEvent struct {
	authenticated
	RoomID  id.RoomID  `json:"room_id"`
	EventID id.EventID `json:"event_id"`
}

func (r getEvent) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	return readJSON(ctx, c, c.BuildClientURL("v3", "rooms", r.RoomID, "event", r.EventID), object)
}
