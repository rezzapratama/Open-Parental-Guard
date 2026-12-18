import assert from "node:assert/strict";
import { test } from "node:test";
import { MAP_HEIGHT, MAP_PAD, MAP_WIDTH, mapUrl, mapView } from "./map.ts";

test("mapView maps the extremes inside the padded viewBox", () => {
  const view = mapView([
    { lat: -6.2, lon: 106.8 },
    { lat: -6.1, lon: 106.9 },
  ]);
  assert.ok(view);
  const left = view.x(106.8);
  const right = view.x(106.9);
  const top = view.y(-6.1);
  const bottom = view.y(-6.2);
  assert.ok(left >= MAP_PAD && right <= MAP_WIDTH - MAP_PAD);
  assert.ok(top >= MAP_PAD && bottom <= MAP_HEIGHT - MAP_PAD);
  assert.ok(left < right);
  assert.ok(top < bottom);
});

test("mapView keeps a single point and degenerate span centered", () => {
  const view = mapView([{ lat: -6.2, lon: 106.8 }]);
  assert.ok(view);
  assert.ok(Math.abs(view.x(106.8) - (MAP_PAD + (MAP_WIDTH - 2 * MAP_PAD) / 2)) < 1e-9);
  assert.ok(Math.abs(view.y(-6.2) - (MAP_PAD + (MAP_HEIGHT - 2 * MAP_PAD) / 2)) < 1e-9);
});

test("mapView returns null without points", () => {
  assert.equal(mapView([]), null);
});

test("zone radius has a floor and grows with meters", () => {
  const view = mapView([{ lat: 0, lon: 0 }]);
  assert.ok(view);
  assert.equal(view.zoneRadius(0), 4);
  assert.ok(view.zoneRadius(10_000) > view.zoneRadius(1_000));
});

test("mapUrl carries the location and zoom", () => {
  assert.equal(
    mapUrl(-6.2, 106.8, 12),
    "https://www.openstreetmap.org/?mlat=-6.2&mlon=106.8#map=12/-6.2/106.8",
  );
});
