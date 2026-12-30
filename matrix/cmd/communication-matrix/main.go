// communication-matrix performs one operation. The last argument is its verb;
// the request (including credentials) comes from stdin.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/id"
)

type session struct {
	Homeserver  string      `json:"homeserver"`
	AccessToken string      `json:"access_token"`
	UserID      id.UserID   `json:"user_id"`
	DeviceID    id.DeviceID `json:"device_id"`
}

type authenticated struct {
	Session session `json:"session"`
}

func (r authenticated) connection() session { return r.Session }

type operation interface {
	connection() session
	perform(context.Context, *mautrix.Client) (any, error)
}

func operationFor(verb string) operation {
	switch verb {
	case "login":
		return new(login)
	case "whoami":
		return new(whoami)
	case "create-room":
		return new(createRoom)
	case "state":
		return new(state)
	case "send":
		return new(send)
	case "upload":
		return new(upload)
	case "sync":
		return new(syncRoom)
	case "gap-part":
		return new(gapPart)
	case "event":
		return new(getEvent)
	case "fetch-picture":
		return new(fetchPicture)
	default:
		return nil
	}
}

type answer struct {
	Answered any      `json:"answered,omitempty"`
	Failed   *failure `json:"failed,omitempty"`
}
type failure struct {
	Refused        *refusal `json:"refused,omitempty"`
	Unreached      string   `json:"unreached,omitempty"`
	Unintelligible string   `json:"unintelligible,omitempty"`
}
type refusal struct {
	Status  int    `json:"status"`
	Errcode string `json:"errcode"`
}

// A badAnswer names a protocol field or shape, never the text we received.
type badAnswer string

func (e badAnswer) Error() string { return string(e) }

func failed(err error) *failure {
	var malformed badAnswer
	var syntax *json.SyntaxError
	var wrongType *json.UnmarshalTypeError
	var httpErr mautrix.HTTPError
	var transport *url.Error
	switch {
	case errors.As(err, &malformed):
		return &failure{Unintelligible: malformed.Error()}
	case errors.As(err, &httpErr) && httpErr.Response != nil && httpErr.WrappedError == nil:
		r := refusal{Status: httpErr.Response.StatusCode}
		if httpErr.RespError != nil {
			r.Errcode = httpErr.RespError.ErrCode
		}
		return &failure{Refused: &r}
	case errors.As(err, &syntax), errors.As(err, &wrongType),
		errors.Is(err, id.ErrInvalidContentURI), errors.Is(err, id.ErrInputNotJSONString):
		return &failure{Unintelligible: "invalid homeserver response"}
	case errors.As(err, &transport):
		return &failure{Unreached: transport.Err.Error()}
	default:
		// SDK errors can include the full request URL or response body.
		return &failure{Unreached: "could not read the homeserver's response"}
	}
}

func run(args []string, in io.Reader, out io.Writer) error {
	flags := flag.NewFlagSet("communication-matrix", flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	limit := flags.Int("sync-limit", 0, "maximum events requested in a sync timeline or gap page")
	flags.Int("gap-pages", 0, "retired: accepted for previously saved program arguments")
	if err := flags.Parse(args); err != nil || flags.NArg() != 1 {
		return errors.New("expected Matrix flags followed by one verb")
	}
	op := operationFor(flags.Arg(0))
	if op == nil {
		return errors.New("unknown Matrix verb")
	}
	input, err := io.ReadAll(in)
	if err != nil {
		return errors.New("could not read the Matrix request")
	}
	data := bytes.TrimSpace(input)
	if len(data) == 0 || data[0] != '{' || json.Unmarshal(data, op) != nil {
		return errors.New("expected one Matrix request object")
	}
	switch intake := op.(type) {
	case *syncRoom:
		intake.intakeLimits = intake.intakeLimits.limited(*limit)
	case *gapPart:
		intake.intakeLimits = intake.intakeLimits.limited(*limit)
	}
	s := op.connection()
	client, err := mautrix.NewClient(s.Homeserver, s.UserID, s.AccessToken)
	var a answer
	if err == nil {
		client.DeviceID = s.DeviceID
		// The outer ProcessCall owns the deadline. A redirect is a Matrix
		// refusal, not permission to repeat a login or post elsewhere.
		client.Client.Timeout = 0
		client.Client.CheckRedirect = func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }
		a.Answered, err = op.perform(context.Background(), client)
	}
	if err != nil {
		a = answer{Failed: failed(err)}
	}
	encoder := json.NewEncoder(out)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(a); err != nil {
		return errors.New("could not write the Matrix answer")
	}
	return nil
}

func main() {
	if err := run(os.Args[1:], os.Stdin, os.Stdout); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
