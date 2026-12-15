// Package tsnetshim embeds one Tailscale node in the app process through
// tsnet, so remote sync needs no separate Tailscale app and no system VPN.
// It exposes only what the Pagari sync client needs: start, stop, a status
// line, and HTTP through the tailnet. No secrets are logged.
package tsnetshim

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"sync"
	"time"

	"tailscale.com/tsnet"
)

// Node is one running tsnet instance.
type Node struct {
	srv  *tsnet.Server
	http *http.Client
}

var (
	mu    sync.Mutex
	nodes = map[int64]*Node{}
	next  int64
)

// Start brings a node up and returns its handle. dir holds the node state;
// authKey is consumed by tsnet and never logged. controlURL may be empty for
// the Tailscale default or set to a Headscale server.
func Start(dir, authKey, hostname, controlURL string) (int64, error) {
	if strings.TrimSpace(dir) == "" || strings.TrimSpace(authKey) == "" {
		return 0, errors.New("dir and auth key are required")
	}
	srv := &tsnet.Server{
		Dir:        dir,
		AuthKey:    authKey,
		Hostname:   hostname,
		ControlURL: controlURL,
		Logf:       func(string, ...any) {},
	}
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()
	if _, err := srv.Up(ctx); err != nil {
		srv.Close()
		return 0, fmt.Errorf("tailnet did not come up: %w", err)
	}
	mu.Lock()
	next++
	handle := next
	nodes[handle] = &Node{srv: srv, http: srv.HTTPClient()}
	mu.Unlock()
	return handle, nil
}

// Stop shuts the node down and drops its state from this process.
func Stop(handle int64) error {
	mu.Lock()
	node := nodes[handle]
	delete(nodes, handle)
	mu.Unlock()
	if node == nil {
		return errors.New("unknown node")
	}
	return node.srv.Close()
}

// Status is a small, content-free line: hostname, tailnet IPs and state.
func Status(handle int64) string {
	mu.Lock()
	node := nodes[handle]
	mu.Unlock()
	if node == nil {
		return "off"
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	st, err := node.srv.Up(ctx)
	if err != nil {
		return "error"
	}
	addrs := fmt.Sprint(st.TailscaleIPs)
	return fmt.Sprintf("%s %s", st.BackendState, addrs)
}

// Get fetches url through the tailnet and returns the body.
func Get(handle int64, url string) (string, error) {
	return do(handle, http.MethodGet, url, "", "")
}

// Post sends body through the tailnet and returns the response body.
func Post(handle int64, url, body, contentType string) (string, error) {
	return do(handle, http.MethodPost, url, body, contentType)
}

func do(handle int64, method, url, body, contentType string) (string, error) {
	mu.Lock()
	node := nodes[handle]
	mu.Unlock()
	if node == nil {
		return "", errors.New("unknown node")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, method, url, strings.NewReader(body))
	if err != nil {
		return "", err
	}
	if contentType != "" {
		req.Header.Set("Content-Type", contentType)
	}
	resp, err := node.http.Do(req)
	if err != nil {
		return "", err
	}
	defer resp.Body.Close()
	out, err := io.ReadAll(io.LimitReader(resp.Body, 4<<20))
	if err != nil {
		return "", err
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return string(out), fmt.Errorf("http %d", resp.StatusCode)
	}
	return string(out), nil
}
