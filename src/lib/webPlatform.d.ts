import 'react';

declare module 'react' {
  interface DialogHTMLAttributes<T> extends HTMLAttributes<T> {
    closedby?: 'any' | 'closerequest' | 'none';
  }

  interface CSSProperties {
    anchorName?: string;
    positionAnchor?: string;
    positionArea?: string;
    positionTryFallbacks?: string;
  }
}

export {};
