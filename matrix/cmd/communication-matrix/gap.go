package main

import (
	"context"
	"encoding/json"
	"net/url"
	"strconv"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/id"
)

func (r syncRoom) closeGap(ctx context.Context, c *mautrix.Client, room id.RoomID, filter, timeline map[string]any) error {
	from := *r.Since
	to, _ := timeline["prev_batch"].(string)
	if from == "" || to == "" {
		return badAnswer("limited timeline lacks a gap boundary")
	}
	tail, ok := timeline["events"].([]any)
	if !ok {
		return badAnswer("limited timeline lacks an events array")
	}
	filterJSON, err := json.Marshal(filter)
	if err != nil {
		return err
	}

	// Keep the sync copy of an overlapping event, in its sync position.
	// Distinct event IDs (including edits) are distinct deliveries.
	seen := make(map[string]bool)
	syncEvents := make([]any, 0, len(tail))
	if err := collect(tail, &syncEvents, seen); err != nil {
		return err
	}
	events := make([]any, 0)
	tokens := make(map[string]bool)
	for page := 0; from != to; page++ {
		if tokens[from] {
			return badAnswer("gap pagination repeated a token")
		}
		if page >= r.pages {
			return badAnswer("gap pagination reached its configured page limit")
		}
		tokens[from] = true
		address := c.BuildURLWithFullQuery(mautrix.ClientURLPath{"v3", "rooms", room, "messages"}, func(q url.Values) {
			q.Set("dir", "f")
			q.Set("from", from)
			q.Set("to", to)
			q.Set("limit", strconv.Itoa(r.limit))
			q.Set("filter", string(filterJSON))
		})
		result, err := readJSON(ctx, c, address, object)
		if err != nil {
			return err
		}
		answer := result.(map[string]any)
		chunk, ok := answer["chunk"].([]any)
		if !ok || answer["start"] != from {
			return badAnswer("invalid gap page")
		}
		if err := collect(chunk, &events, seen); err != nil {
			return err
		}
		end, more := answer["end"]
		if !more {
			break // The server has no further visible events in this range.
		}
		from, ok = end.(string)
		if !ok || from == "" {
			return badAnswer("invalid gap pagination token")
		}
	}

	// Neither the partial history nor the new sync cursor leaves this
	// operation on failure. The Nexus will listen from the same since.
	timeline["events"] = append(events, syncEvents...)
	timeline["limited"] = false
	return nil
}

func collect(chunk []any, events *[]any, seen map[string]bool) error {
	for _, value := range chunk {
		event, _ := value.(map[string]any)
		key, _ := event["event_id"].(string)
		if key == "" {
			return badAnswer("a gap event has no event ID")
		}
		if !seen[key] {
			seen[key] = true
			*events = append(*events, event)
		}
	}
	return nil
}
