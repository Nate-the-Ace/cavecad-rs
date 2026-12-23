// Colours for the 3D view: the map's paper is the open cave's Map Style paper (the same whatever the app theme); the
// overlay colours are read from the app's CSS variables so light and dark both work.
import * as THREE from 'three';
import { paperColor, paperInk } from '../ink';

export interface ViewTheme {
  /** The cave's paper (Map Style), whatever the app theme. */
  bg: THREE.Color;
  /** A colour that reads on that paper (near black on light paper, near white on dark), for the grid. */
  paperInk: THREE.Color;
  text: THREE.Color;
  muted: THREE.Color;
  accent: THREE.Color;
  warn: THREE.Color;
  danger: THREE.Color;
  /** CSS strings for the 2D overlay. */
  css: { text: string; muted: string; danger: string; line: string; panel: string };
}

/** A palette colour (`#rrggbb`) as a three.js colour. */
export function inkColor(color: string): THREE.Color {
  return new THREE.Color(color);
}

export function readTheme(): ViewTheme {
  const style = getComputedStyle(document.documentElement);
  const v = (name: string) => style.getPropertyValue(name).trim();
  return {
    bg: new THREE.Color(paperColor()),
    paperInk: new THREE.Color(paperInk()),
    text: new THREE.Color(v('--text')),
    muted: new THREE.Color(v('--muted')),
    accent: new THREE.Color(v('--accent')),
    warn: new THREE.Color(v('--warn')),
    danger: new THREE.Color(v('--danger')),
    css: { text: v('--text'), muted: v('--muted'), danger: v('--danger'), line: v('--line'), panel: v('--panel') },
  };
}

/** Low = blue, high = warm, so depth reads at a glance. `t` runs 0..1. */
export function elevationColor(t: number): THREE.Color {
  return new THREE.Color().setHSL((220 - 200 * Math.min(1, Math.max(0, t))) / 360, 0.75, 0.58);
}
