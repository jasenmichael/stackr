/** Mirror stackr-gui `choice_command` — argv for one doctor choice (includes `--yes`). */
export function choiceCommand(
  choice: string,
  app?: string | null,
  dependency?: string | null,
): { label: string; args: string[] } | null {
  if (choice === 'core-sync') {
    return { label: 'Core sync', args: ['core', 'sync', '--yes'] }
  }
  if (choice === 'enable-dependency') {
    if (!dependency) return null
    return { label: 'Enable dependency', args: ['enable', dependency, '--yes'] }
  }
  if (!app) return null
  switch (choice) {
    case 'install':
      return { label: 'Install', args: ['install', app, '--yes'] }
    case 'reinstall':
      return { label: 'Reinstall', args: ['install', app, '--force', '--yes'] }
    case 'uninstall':
      return { label: 'Uninstall', args: ['uninstall', app, '--yes'] }
    case 'uninstall-anyway':
      return { label: 'Uninstall anyway', args: ['uninstall', app, '--force', '--yes'] }
    case 'enable':
      return { label: 'Enable', args: ['enable', app, '--yes'] }
    case 'adopt':
      return { label: 'Adopt', args: ['adopt', app, '--yes'] }
    case 'adopt-reinstall':
      return { label: 'Adopt (reinstall)', args: ['adopt', app, '--reinstall', '--yes'] }
    default:
      return null
  }
}

export type DoctorFix = { label: string; args: string[] }

export function fixesForIssue(issue: Record<string, unknown>): DoctorFix[] {
  const app = typeof issue.app === 'string' ? issue.app : null
  const dependency = typeof issue.dependency === 'string' ? issue.dependency : null
  const choices = Array.isArray(issue.choices) ? issue.choices.map(String) : []
  const out: DoctorFix[] = []
  for (const c of choices) {
    const fix = choiceCommand(c, app, dependency)
    if (fix) out.push(fix)
  }
  return out
}

export function kindLabel(issue: Record<string, unknown>): string {
  const kind = issue.kind
  let raw = 'issue'
  if (typeof kind === 'string') raw = kind
  else if (kind && typeof kind === 'object' && 'kind' in kind) {
    raw = String((kind as { kind: unknown }).kind)
  }
  return raw.replace(/-/g, ' ')
}
