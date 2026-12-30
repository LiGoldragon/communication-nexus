package main

import (
	"context"
	"encoding/json"
	"net/url"
	"strconv"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/id"
)

// A part consumes one Matrix page and no more. The caller keeps the page's
// continuation with its completed work before asking for another.
type gapPart struct {
	authenticated
	RoomID id.RoomID       `json:"room_id"`
	Filter json.RawMessage `json:"filter"`
	From   string          `json:"from"`
	Until  string          `json:"until"`
	intakeLimits
}

func (r gapPart) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	if r.From == "" || r.Until == "" || r.From == r.Until {
		return nil, badAnswer("gap part lacks distinct boundaries")
	}
	return r.intakeLimits.bounded(func(limit int, _ bool) (any, error) {
		address := c.BuildURLWithFullQuery(mautrix.ClientURLPath{"v3", "rooms", r.RoomID, "messages"}, func(q url.Values) {
			q.Set("dir", "f")
			q.Set("from", r.From)
			q.Set("to", r.Until)
			q.Set("limit", strconv.Itoa(limit))
			q.Set("filter", string(r.Filter))
		})
		result, err := readJSON(ctx, c, address, object)
		if err != nil {
			return nil, err
		}
		response := result.(map[string]any)
		events, ok := response["chunk"].([]any)
		if !ok || response["start"] != r.From {
			return nil, badAnswer("invalid gap page")
		}
		part := map[string]any{"events": wordsOnly(events)}
		if end, more := response["end"]; more {
			token, ok := end.(string)
			if !ok || token == "" || token == r.From {
				return nil, badAnswer("invalid or repeated gap pagination token")
			}
			if token != r.Until {
				part["next"] = token
			}
		}
		return part, nil
	})
}

// Keep only fields the reader consumes. Unrelated room data and Matrix
// extensions never count against the transport of the living's words.
func wordsOnly(events []any) []any {
	words := make([]any, 0, len(events))
	for _, value := range events {
		event, ok := value.(map[string]any)
		if !ok || event["type"] != "m.room.message" {
			continue
		}
		content, _ := event["content"].(map[string]any)
		said := selectFields(content, "msgtype", "body", "filename")
		if relation, ok := content["m.relates_to"].(map[string]any); ok {
			related := selectFields(relation, "rel_type", "event_id")
			if reply, ok := relation["m.in_reply_to"].(map[string]any); ok {
				related["m.in_reply_to"] = selectFields(reply, "event_id")
			}
			said["m.relates_to"] = related
		}
		if replacement, ok := content["m.new_content"].(map[string]any); ok {
			said["m.new_content"] = selectFields(replacement, "msgtype", "body", "filename")
		}
		kept := selectFields(event, "type", "event_id", "sender")
		kept["content"] = said
		words = append(words, kept)
	}
	return words
}

func selectFields(source map[string]any, names ...string) map[string]any {
	kept := make(map[string]any)
	for _, name := range names {
		if value, there := source[name]; there {
			kept[name] = value
		}
	}
	return kept
}
