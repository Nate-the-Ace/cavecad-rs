// The colour roles (cave-style's Ink) a palette entry names. The colours themselves now come resolved from the cave's
// Map Style (`TypeStyle.color`), so the map draws the same whatever the app theme.

export type InkRole =
  | 'text'
  | 'muted'
  | 'accent'
  | 'warn'
  | 'danger'
  | 'station'
  | 'geology'
  | 'survey'
  | 'splay'
  | 'sweep'
  | 'passage'
  | 'relief'
  | 'water'
  | 'formation'
  | 'biology'
  | 'archaeology'
  | 'rigging';
