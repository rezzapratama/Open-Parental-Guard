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
	"log"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"pagari/tsnetshim/internal/tsnetpatch"
)

// Node is one running tsnet instance.
type Node struct {
	srv  *tsnetpatch.Server
	http *http.Client
}

var (
	mu    sync.Mutex
	nodes = map[int64]*Node{}
	next  int64
)

// assumeNetworkUpEnv is read by tailscale's ipnlocal before it pauses the
// control client; the static netmon snapshot cannot see interfaces in the
// app sandbox.
const assumeNetworkUpEnv = "TS_ASSUME_NETWORK_UP_FOR_TEST"

// SetNetworkUp tells tsnet whether Android has a network right now. Call it
// before Start. It only affects the initial control connection.
func SetNetworkUp(up bool) {
	value := "0"
	if up {
		value = "1"
	}
	os.Setenv(assumeNetworkUpEnv, value)
}

// Start brings a node up and returns its handle. dir holds the node state;
// authKey is consumed by tsnet and never logged. controlURL may be empty for
// the Tailscale default or set to a Headscale server.
func Start(dir, authKey, hostname, controlURL string) (int64, error) {
	if strings.TrimSpace(dir) == "" {
		return 0, errors.New("dir is required")
	}
	// Android has no writable /tmp, and logpolicy falls back to os.MkdirTemp
	// when HOME and the working directory are unusable. Point TMPDIR at the
	// app-private state dir first.
	tmp := filepath.Join(dir, "tmp")
	if err := os.MkdirAll(tmp, 0o700); err != nil {
		return 0, fmt.Errorf("temp dir: %w", err)
	}
	if err := os.Setenv("TMPDIR", tmp); err != nil {
		return 0, fmt.Errorf("temp dir env: %w", err)
	}
	// The Android sandbox hides interfaces from Go, so the static netmon state
	// looks offline and the control client stays paused. Java sets the real
	// value from ConnectivityManager; default to up for tests and CLI use.
	if os.Getenv(assumeNetworkUpEnv) == "" {
		if err := os.Setenv(assumeNetworkUpEnv, "1"); err != nil {
			return 0, fmt.Errorf("network env: %w", err)
		}
	}
	srv := &tsnetpatch.Server{
		Dir:        dir,
		AuthKey:    authKey,
		Hostname:   hostname,
		ControlURL: controlURL,
		Logf: func(format string, a ...any) {
			msg := fmt.Sprintf(format, a...)
			if strings.Contains(msg, "tskey-") {
				return
			}
			log.Printf("%s", msg)
		},
	}
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()
	if _, err := srv.Up(ctx); err != nil {
		if lc, lerr := srv.LocalClient(); lerr == nil {
			if st, serr := lc.Status(ctx); serr == nil {
				log.Printf("tailnet state %s authURL=%t addrs=%d", st.BackendState, st.AuthURL != "", len(st.TailscaleIPs))
			}
		}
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

// Probe opens and closes one TCP connection through the tailnet. It proves
// the dashboard address is reachable without trusting its self-signed TLS.
func Probe(handle int64, address string) (string, error) {
	mu.Lock()
	node := nodes[handle]
	mu.Unlock()
	if node == nil {
		return "", errors.New("unknown node")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	conn, err := node.srv.Dial(ctx, "tcp", address)
	if err != nil {
		return "", err
	}
	defer conn.Close()
	return conn.RemoteAddr().String(), nil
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
