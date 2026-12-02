// backend の GET /health に対応する(backend/src/domain/health.rs と型を合わせる)
export type Health = { status: string; service: string };

export async function fetchHealth(baseUrl = "/api"): Promise<Health> {
  const res = await fetch(`${baseUrl}/health`);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return (await res.json()) as Health;
}
