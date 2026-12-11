package main

import (
	"context"
	"crypto/rand"
	"encoding/json"
	"net/http"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/event"
	"maunium.net/go/mautrix/id"
)

type login struct {
	Homeserver               string      `json:"homeserver"`
	User                     string      `json:"user"`
	Password                 string      `json:"password"`
	DeviceID                 id.DeviceID `json:"device_id"`
	InitialDeviceDisplayName string      `json:"initial_device_display_name"`
}

func (r login) connection() session { return session{Homeserver: r.Homeserver} }

type identity struct {
	UserID   id.UserID   `json:"user_id"`
	DeviceID id.DeviceID `json:"device_id,omitempty"`
}
type loginAnswer struct {
	identity
	AccessToken string `json:"access_token"`
}

func (r login) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	a, err := c.Login(ctx, &mautrix.ReqLogin{
		Type: mautrix.AuthTypePassword, Identifier: mautrix.UserIdentifier{Type: mautrix.IdentifierTypeUser, User: r.User},
		Password: r.Password, DeviceID: r.DeviceID, InitialDeviceDisplayName: r.InitialDeviceDisplayName,
	})
	if err != nil {
		return nil, err
	}
	if a == nil || a.UserID == "" || a.AccessToken == "" || a.DeviceID == "" {
		return nil, badAnswer("login response lacks user_id, device_id or access_token")
	}
	return loginAnswer{identity{a.UserID, a.DeviceID}, a.AccessToken}, nil
}

type whoami struct{ authenticated }

func (whoami) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	a, err := c.Whoami(ctx)
	if err != nil {
		return nil, err
	}
	if a == nil || a.UserID == "" {
		return nil, badAnswer("whoami response lacks user_id")
	}
	return identity{a.UserID, a.DeviceID}, nil
}

type createRoom struct {
	authenticated
	Request json.RawMessage `json:"request"`
}

func (r createRoom) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	// Keep the createRoom body under the translator's control, including
	// extension fields not represented by mautrix.ReqCreateRoom.
	var a mautrix.RespCreateRoom
	_, err := c.MakeRequest(ctx, http.MethodPost, c.BuildClientURL("v3", "createRoom"), r.Request, &a)
	if err != nil {
		return nil, err
	}
	if a.RoomID == "" {
		return nil, badAnswer("createRoom response lacks room_id")
	}
	return a, nil
}

type send struct {
	authenticated
	RoomID    id.RoomID       `json:"room_id"`
	EventType string          `json:"event_type"`
	Content   json.RawMessage `json:"content"`
}

func (r send) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	// The client is new for each call: the transaction must be fresh across
	// processes, not merely within one client's counter.
	a, err := c.SendMessageEvent(ctx, r.RoomID, event.NewEventType(r.EventType), r.Content, mautrix.ReqSendEvent{TransactionID: rand.Text()})
	if err != nil {
		return nil, err
	}
	if a == nil || a.EventID == "" {
		return nil, badAnswer("send response lacks event_id")
	}
	return mautrix.RespSendEvent{EventID: a.EventID}, nil
}

type upload struct {
	authenticated
	MediaType string `json:"media_type"`
	Bytes     []byte `json:"bytes"`
}

func (r upload) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	a, err := c.UploadBytes(ctx, r.Bytes, r.MediaType)
	if err != nil {
		return nil, err
	}
	if a == nil || a.ContentURI.IsEmpty() {
		return nil, badAnswer("upload response lacks content_uri")
	}
	return a, nil
}
