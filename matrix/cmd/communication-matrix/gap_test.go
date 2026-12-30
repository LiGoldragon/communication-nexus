package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"sync"
	"testing"
)

func playedAnswer(t *testing.T, verb, request string) (json.RawMessage, failure) {
	t.Helper()
	var out bytes.Buffer
	if err := run([]string{"--gap-pages=1", verb}, strings.NewReader(request), &out); err != nil {
		t.Fatal(err)
	}
	var result struct {
		Answered json.RawMessage
		Failed   failure
	}
	if err := json.Unmarshal(out.Bytes(), &result); err != nil {
		t.Fatal(err)
	}
	return result.Answered, result.Failed
}

func TestGapPart(t *testing.T) {
	for _, tc := range []struct {
		name, page, next, failure string
	}{
		{"no visible history left", `{"start":"since","chunk":[]}`, "", ""},
		{"boundary reached", `{"start":"since","chunk":[],"end":"tail"}`, "", ""},
		{"empty page has continuation", `{"start":"since","chunk":[],"end":"middle"}`, "middle", ""},
		{"repeated token", `{"start":"since","chunk":[],"end":"since"}`, "", "repeated gap pagination token"},
		{"no chunk", `{"start":"since"}`, "", "invalid gap page"},
		{"wrong start", `{"start":"elsewhere","chunk":[]}`, "", "invalid gap page"},
		{"malformed end", `{"start":"since","chunk":[],"end":false}`, "", "invalid or repeated gap pagination token"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				q := r.URL.Query()
				if r.URL.Path != "/_matrix/client/v3/rooms/!r:test/messages" ||
					q.Get("from") != "since" || q.Get("to") != "tail" || q.Get("dir") != "f" || q.Get("limit") != "5" {
					t.Errorf("unexpected request %s", r.URL)
				}
				w.Header().Set("Content-Type", "application/json")
				fmt.Fprint(w, tc.page)
			}))
			defer srv.Close()
			in := fmt.Sprintf(`{"session":{"homeserver":%q},"room_id":"!r:test",
				"from":"since","until":"tail","filter":{},"sync_limit":5,"part_bytes":256,"wire_bytes":4096}`, srv.URL)
			answered, failed := playedAnswer(t, "gap-part", in)
			if tc.failure != "" {
				if answered != nil || !strings.Contains(failed.Unintelligible, tc.failure) {
					t.Fatalf("want failure %q; got %s / %+v", tc.failure, answered, failed)
				}
			} else {
				var part struct {
					Events []json.RawMessage
					Next   string
				}
				if err := json.Unmarshal(answered, &part); err != nil || part.Events == nil || part.Next != tc.next {
					t.Fatalf("want an empty part next=%q; got %s / %+v", tc.next, answered, failed)
				}
			}
		})
	}
}

func TestSyncRefetchesAtSameCursorWithoutAnotherLongPoll(t *testing.T) {
	var (
		mu        sync.Mutex
		requested []string
	)
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		q := r.URL.Query()
		if r.URL.Path != "/_matrix/client/v3/sync" || q.Get("since") != "seed" {
			t.Errorf("unexpected request %s", r.URL)
		}
		var filter struct {
			Room struct{ Timeline struct{ Limit int } }
		}
		if err := json.Unmarshal([]byte(q.Get("filter")), &filter); err != nil {
			t.Error(err)
		}
		limit := filter.Room.Timeline.Limit
		mu.Lock()
		requested = append(requested, fmt.Sprintf("%d/%s", limit, q.Get("timeout")))
		mu.Unlock()
		events := make([]any, limit)
		for i := range events {
			events[i] = map[string]any{"type": "m.room.message", "event_id": fmt.Sprintf("$%d", i),
				"content": map[string]any{"body": strings.Repeat("x", 128), "ignored": strings.Repeat("x", 3000)}}
		}
		w.Header().Set("Content-Type", "application/json")
		timeline := map[string]any{"limited": true, "prev_batch": fmt.Sprintf("tail%d", limit), "events": events}
		if err := json.NewEncoder(w).Encode(map[string]any{
			"next_batch": "next", "rooms": map[string]any{"join": map[string]any{"!r:test": map[string]any{"timeline": timeline}}},
		}); err != nil {
			t.Error(err)
		}
	}))
	defer srv.Close()
	in := fmt.Sprintf(`{"session":{"homeserver":%q},"since":"seed","timeout_ms":2000,
		"filter":{"room":{"rooms":["!r:test"],"timeline":{}}},
		"sync_limit":4,"part_bytes":300,"wire_bytes":4096}`, srv.URL)
	answered, failed := playedAnswer(t, "sync", in)
	mu.Lock()
	defer mu.Unlock()
	if !reflect.DeepEqual(requested, []string{"4/2000", "2/0", "1/0"}) ||
		!bytes.Contains(answered, []byte(`"prev_batch":"tail1"`)) || bytes.Contains(answered, []byte("ignored")) {
		t.Fatalf("requested %v, answered %s / %+v", requested, answered, failed)
	}
}
