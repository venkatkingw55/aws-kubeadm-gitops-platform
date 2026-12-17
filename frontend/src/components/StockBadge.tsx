export function StockBadge({ label }: { label: string }) {
  const tone =
    label === "Out of Stock"
      ? "bg-rose-100 text-rose-800"
      : label === "Low Stock"
        ? "bg-amber-100 text-amber-900"
        : "bg-emerald-100 text-emerald-800";
  return <span className={`rounded-full px-2 py-0.5 text-xs font-medium ${tone}`}>{label}</span>;
}
