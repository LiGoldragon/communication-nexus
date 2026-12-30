package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
)

func TestSyncGap(t *testing.T) {
	for _, tc := range []struct {
		name, boundary, page, failure string
		calls                         int
	}{
		{"no visible history left", "tail", `{"start":"since","chunk":[]}`, "", 1},
		{"missing boundary", "", "", "lacks a gap boundary", 0},
		{"repeated token", "tail", `{"start":"since","chunk":[],"end":"since"}`, "repeated a token", 1},
		{"page limit", "tail", `{"start":"since","chunk":[],"end":"middle"}`, "configured page limit", 1},
		{"no chunk", "tail", `{"start":"since"}`, "invalid gap page", 1},
		{"wrong start", "tail", `{"start":"elsewhere","chunk":[]}`, "invalid gap page", 1},
		{"malformed end", "tail", `{"start":"since","chunk":[],"end":false}`, "invalid gap pagination token", 1},
	} {
		t.Run(tc.name, func(t *testing.T) {
			var calls atomic.Int32
			srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.Header().Set("Content-Type", "application/json")
				switch r.URL.Path {
				case "/_matrix/client/v3/sync":
					fmt.Fprintf(w, `{"next_batch":"next","rooms":{"join":{"!r:test":{"timeline":
						{"limited":true,"prev_batch":%q,"events":[{"event_id":"$tail"}]}}}}}`, tc.boundary)
				case "/_matrix/client/v3/rooms/!r:test/messages":
					calls.Add(1)
					fmt.Fprint(w, tc.page)
				default:
					t.Errorf("unexpected path %q", r.URL.Path)
					w.WriteHeader(http.StatusNotFound)
				}
			}))
			defer srv.Close()
			var out bytes.Buffer
			in := fmt.Sprintf(`{"session":{"homeserver":%q},"since":"since",
				"filter":{"room":{"rooms":["!r:test"],"timeline":{"types":["m.room.message"]}}}}`, srv.URL)
			if err := run([]string{"--sync-limit=5", "--gap-pages=1", "sync"}, strings.NewReader(in), &out); err != nil {
				t.Fatal(err)
			}
			var result struct {
				Answered json.RawMessage
				Failed   failure
			}
			if err := json.Unmarshal(out.Bytes(), &result); err != nil {
				t.Fatal(err)
			}
			if got := calls.Load(); int(got) != tc.calls {
				t.Errorf("messages calls = %d, want %d", got, tc.calls)
			}
			if tc.failure == "" {
				if !bytes.Contains(result.Answered, []byte(`"limited":false`)) ||
					!bytes.Contains(result.Answered, []byte(`"$tail"`)) {
					t.Errorf("did not return the completed timeline: %s", out.Bytes())
				}
			} else if result.Answered != nil || !strings.Contains(result.Failed.Unintelligible, tc.failure) {
				t.Errorf("did not fail the listen as %q: %s", tc.failure, out.Bytes())
			}
		})
	}
}
