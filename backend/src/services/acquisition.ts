import { prisma } from "./db.js";

export function channelFrom(body: Record<string, unknown>, query: Record<string, unknown>) {
  const value = body?.acquisitionChannel ?? query.channel ?? query.ref ?? query.utm_source ?? query.utm_campaign;
  if (value === undefined) return undefined;
  return typeof value === "string" && /^[a-z0-9][a-z0-9._-]{0,79}$/i.test(value)
    ? value.toLowerCase() : null;
}

export async function acquisitionReport() {
  const [loans, drafts] = await prisma.$transaction([
    prisma.loanApplication.groupBy({
      by: ["acquisitionChannel", "status"], where: { deletedAt: null }, _count: true,
    }),
    prisma.applicationProgress.groupBy({ by: ["acquisitionChannel"], _count: true }),
  ]);
  const totals = new Map<string | null, { started: number; completed: number; approved: number }>();
  for (const row of [...loans, ...drafts.map((d: { acquisitionChannel: string | null; _count: number }) => ({ ...d, status: "Draft" }))]) {
    const counts = totals.get(row.acquisitionChannel) ?? { started: 0, completed: 0, approved: 0 };
    counts.started += row._count;
    if (row.status !== "Draft") counts.completed += row._count;
    if (["Approved", "Disbursing", "Repaying", "Completed"].includes(row.status)) counts.approved += row._count;
    totals.set(row.acquisitionChannel, counts);
  }
  return Array.from(totals, ([channel, counts]) => ({
    channel, ...counts,
    completionRate: counts.completed / counts.started,
    approvalRate: counts.approved / counts.started,
  }));
}
