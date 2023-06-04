export interface ParsedTraceRecord {
  flightId: string;
  runway: "N" | "S";
  touchdownTime: number;
  terminal: string;
  tailId: string;
  delaySecs: number;
  cancelled: boolean;
  wasFrozen: boolean;
  churned: boolean;
}

export function parseRwtrc01Preview(raw: string): {
  magic: string;
  recordCount: number;
  records: ParsedTraceRecord[];
} {
  const lines = raw.trim().split("\n");
  if (lines.length < 2) {
    throw new Error("RWTRC01 stream empty");
  }
  const hdr = JSON.parse(lines[0]) as {
    magic: string;
    record_count: number;
    base_time_secs: number;
  };
  let curT = hdr.base_time_secs;
  const records: ParsedTraceRecord[] = [];
  for (let i = 1; i < lines.length; i++) {
    const line = lines[i];
    if (line.startsWith("SHA256:")) break;
    const parts = line.split("|");
    if (parts.length !== 12) continue;
    curT += Number(parts[2]);
    const flags = Number(parts[11]);
    records.push({
      flightId: parts[0],
      runway: parts[1] as "N" | "S",
      touchdownTime: curT,
      terminal: parts[6],
      tailId: parts[7],
      delaySecs: Number(parts[9]),
      cancelled: (flags & 1) !== 0,
      wasFrozen: (flags & 2) !== 0,
      churned: (flags & 4) !== 0,
    });
  }
  return { magic: hdr.magic, recordCount: hdr.record_count, records };
}
