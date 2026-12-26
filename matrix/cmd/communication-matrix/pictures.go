package main

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/crypto/attachment"
	"maunium.net/go/mautrix/event"
	"maunium.net/go/mautrix/id"
)

type fetchPicture struct {
	authenticated
	RoomID        id.RoomID  `json:"room_id"`
	SourceEvent   id.EventID `json:"source_event_id"`
	OriginalEvent id.EventID `json:"original_event_id"`
	Sender        id.UserID  `json:"sender"`
	Edited        bool       `json:"edited"`
	Directory     string     `json:"directory"`
	MaxBytes      int64      `json:"max_bytes"`
}

type pictureAnswer struct {
	Path   string `json:"path,omitempty"`
	Reason string `json:"reason,omitempty"`
}

type imageContent struct {
	Type event.MessageType        `json:"msgtype"`
	URL  id.ContentURIString      `json:"url"`
	File *event.EncryptedFileInfo `json:"file"`
}

type imageEvent struct {
	imageContent
	NewContent *imageContent    `json:"m.new_content"`
	Relation   *event.RelatesTo `json:"m.relates_to"`
}

// This lookup is scoped to the configured room. A sync's image marker is not
// authority to download a URI: obtain it from the exact authenticated event.
func (r fetchPicture) image(ctx context.Context, c *mautrix.Client) (*imageContent, error) {
	const other = badAnswer("the event is not a picture of that message")
	heard, err := c.GetEvent(ctx, r.RoomID, r.SourceEvent)
	if err != nil {
		return nil, err
	}
	if heard == nil || heard.Type != event.EventMessage ||
		heard.ID != r.SourceEvent || heard.Sender != r.Sender ||
		(heard.RoomID != "" && heard.RoomID != r.RoomID) {
		return nil, other
	}
	var content imageEvent
	if err := json.Unmarshal(heard.Content.VeryRaw, &content); err != nil {
		return nil, err
	}
	image := &content.imageContent
	if r.Edited {
		if content.Relation == nil || content.Relation.Type != event.RelReplace ||
			content.Relation.EventID != r.OriginalEvent || r.SourceEvent == r.OriginalEvent {
			return nil, other
		}
		image = content.NewContent
	} else if r.SourceEvent != r.OriginalEvent ||
		(content.Relation != nil && content.Relation.Type == event.RelReplace) {
		return nil, other
	}
	if image == nil || image.Type != event.MsgImage {
		return nil, other
	}
	return image, nil
}

// What came, and is not saved.
type unsavable string

func (e unsavable) Error() string { return string(e) }

const (
	errPictureLimit   = unsavable("the attachment exceeds the configured size limit")
	errPictureDecrypt = unsavable("the attachment could not be decrypted or verified")
)

// Use the SDK to address the authenticated media endpoint on our homeserver.
// Own the response stream here so even a non-200 body is never buffered.
func (image imageContent) download(ctx context.Context, c *mautrix.Client, maxBytes int64) ([]byte, error) {
	url := image.URL
	if image.File != nil {
		if image.File.Version != attachment.VersionAES256CTR {
			return nil, errPictureDecrypt
		}
		url = image.File.URL
	}
	mxc, err := url.Parse()
	if err != nil || !mxc.IsValid() {
		return nil, badAnswer("the attachment has no valid Matrix media URI")
	}
	address := c.BuildClientURL("v1", "media", "download", mxc.Homeserver, mxc.FileID)
	request, err := http.NewRequestWithContext(ctx, http.MethodGet, address, nil)
	if err != nil {
		return nil, err
	}
	request.Header.Set("Authorization", "Bearer "+c.AccessToken)
	response, err := c.Client.Do(request)
	if err != nil {
		return nil, err
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return nil, mautrix.HTTPError{Response: response}
	}
	if response.ContentLength > maxBytes {
		return nil, errPictureLimit
	}
	data, err := io.ReadAll(io.LimitReader(response.Body, maxBytes))
	if err != nil {
		return nil, err
	}
	if int64(len(data)) == maxBytes {
		switch _, err := io.CopyN(io.Discard, response.Body, 1); err {
		case nil:
			return nil, errPictureLimit
		case io.EOF:
		default:
			return nil, err
		}
	}
	if image.File != nil && image.File.DecryptInPlace(data) != nil {
		return nil, errPictureDecrypt
	}
	if len(data) == 0 {
		return nil, unsavable("the attachment is empty")
	}
	return data, nil
}

func (r fetchPicture) perform(ctx context.Context, c *mautrix.Client) (any, error) {
	image, err := r.image(ctx, c)
	if err != nil {
		return nil, err
	}
	data, err := image.download(ctx, c, r.MaxBytes)
	var kept unsavable
	switch {
	case errors.As(err, &kept):
		return pictureAnswer{Reason: err.Error()}, nil
	case err != nil:
		return nil, err
	}
	path, err := r.save(data)
	if err != nil {
		return pictureAnswer{Reason: err.Error()}, nil
	}
	return pictureAnswer{Path: path}, nil
}

// Neither a filename nor a path supplied by a Matrix user enters the
// destination. Suffixes come only from recognized image signatures.
func (r fetchPicture) save(data []byte) (string, error) {
	if err := os.Mkdir(r.Directory, 0o700); err != nil && !errors.Is(err, os.ErrExist) {
		return "", err
	}
	before, err := os.Lstat(r.Directory)
	if err != nil {
		return "", err
	}
	if !before.IsDir() || before.Mode().Perm()&0o077 != 0 {
		return "", errors.New("media directory is not private")
	}
	root, err := os.OpenRoot(r.Directory)
	if err != nil {
		return "", err
	}
	defer root.Close()
	opened, err := root.Stat(".")
	if err != nil || !os.SameFile(before, opened) {
		return "", errors.New("media directory changed")
	}
	temp := ".incoming-" + rand.Text()
	file, err := root.OpenFile(temp, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o600)
	if err != nil {
		return "", err
	}
	defer root.Remove(temp)
	_, writeErr := file.Write(data)
	if writeErr == nil {
		writeErr = file.Sync()
	}
	if err := errors.Join(writeErr, file.Close()); err != nil {
		return "", err
	}
	digest := sha256.Sum256([]byte(r.SourceEvent))
	name := fmt.Sprintf("%x%s", digest, imageSuffix(data))
	if err := root.Rename(temp, name); err != nil {
		return "", err
	}
	dir, err := root.Open(".")
	if err != nil {
		return "", err
	}
	if err := errors.Join(dir.Sync(), dir.Close()); err != nil {
		return "", err
	}
	return filepath.Join(r.Directory, name), nil
}

func imageSuffix(data []byte) string {
	kind := http.DetectContentType(data)
	switch kind {
	case "image/jpeg":
		return ".jpg"
	case "image/png", "image/gif", "image/webp", "image/bmp":
		return "." + kind[len("image/"):]
	default:
		return ""
	}
}
