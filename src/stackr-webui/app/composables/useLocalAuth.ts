export function localAuthToken(): string {
  const token = useState<string>('stackr-local-token').value
  if (!token) {
    throw new Error('local authorization token unavailable; reload stackr webui')
  }
  return token
}

export function localAuthHeaders(): { Authorization: string } {
  return { Authorization: `Bearer ${localAuthToken()}` }
}
