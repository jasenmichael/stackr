/** Shared live run log for mutating actions (WebSocket / SSE). */
export function useStackrLiveLog() {
  const lines = useState<string[]>('stackrLiveLogLines', () => [])
  const open = useState('stackrLiveLogOpen', () => false)
  const running = useState('stackrLiveLogRunning', () => false)

  function clear() {
    lines.value = []
  }

  function append(line: string) {
    open.value = true
    const next = lines.value.length > 400
      ? lines.value.slice(-400)
      : lines.value.slice()
    next.push(line)
    lines.value = next
  }

  function start(label?: string) {
    clear()
    open.value = true
    running.value = true
    if (label) append(`$ stackr ${label}`)
  }

  function stop() {
    running.value = false
  }

  return { lines, open, running, clear, append, start, stop }
}
