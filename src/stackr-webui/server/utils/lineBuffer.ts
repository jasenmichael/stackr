/** JSON events on `/ws/run` and `/api/run-stream`. */
export type StreamEvent
  = | { type: 'line'; stream: 'stdout' | 'stderr'; text: string }
    | { type: 'done'; ok: boolean; code: number | null; output: string; args: string[]; bin?: string }
    | { type: 'error'; message: string }
