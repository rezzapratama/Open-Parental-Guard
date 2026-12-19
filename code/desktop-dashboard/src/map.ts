// Peta lokasi: proyeksi titik lat/lon ke viewBox SVG dan URL peta luar.
// Murni tanpa DOM, sehingga aturannya dapat diuji.

export interface MapPoint {
  lat: number;
  lon: number;
}

export const MAP_WIDTH = 400;
export const MAP_HEIGHT = 260;
export const MAP_PAD = 20;
const METERS_PER_DEGREE_LAT = 111_320;

export interface MapView {
  x: (lon: number) => number;
  y: (lat: number) => number;
  zoneRadius: (radiusM: number) => number;
}

/** Menyusun proyeksi untuk semua titik, atau null bila tidak ada titik. */
export function mapView(points: MapPoint[]): MapView | null {
  if (points.length === 0) return null;
  const latMin = Math.min(...points.map((p) => p.lat));
  const latMax = Math.max(...points.map((p) => p.lat));
  const lonMin = Math.min(...points.map((p) => p.lon));
  const lonMax = Math.max(...points.map((p) => p.lon));
  const padLat = Math.max((latMax - latMin) * 0.15, 0.002);
  const padLon = Math.max((lonMax - lonMin) * 0.15, 0.002);
  const innerW = MAP_WIDTH - 2 * MAP_PAD;
  const innerH = MAP_HEIGHT - 2 * MAP_PAD;
  return {
    x: (lon) => MAP_PAD + ((lon - lonMin + padLon) / (lonMax - lonMin + 2 * padLon)) * innerW,
    y: (lat) => MAP_PAD + ((latMax + padLat - lat) / (latMax - latMin + 2 * padLat)) * innerH,
    zoneRadius: (radiusM) => Math.max(4, (radiusM / METERS_PER_DEGREE_LAT) * innerH),
  };
}

/** Tautan OpenStreetMap untuk satu lokasi. */
export function mapUrl(lat: number, lon: number, zoom = 16): string {
  return `https://www.openstreetmap.org/?mlat=${lat}&mlon=${lon}#map=${zoom}/${lat}/${lon}`;
}
