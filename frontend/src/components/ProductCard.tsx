import { Link } from "react-router-dom";
import { money } from "../api/client";
import type { Product } from "../api/types";
import { StockBadge } from "./StockBadge";

const tones: Record<string, string> = {
  electronics: "bg-stone-800",
  home: "bg-amber-800",
  outdoors: "bg-emerald-900",
  apparel: "bg-orange-900",
};

export function ProductCard({ product }: { product: Product }) {
  return (
    <Link
      to={`/products/${product.id}`}
      className="group flex flex-col overflow-hidden rounded-2xl bg-white shadow-sm ring-1 ring-stone-200 transition hover:-translate-y-0.5 hover:shadow-md"
    >
      <div className={`flex h-36 items-end p-4 text-white ${tones[product.category_slug] ?? "bg-stone-700"}`}>
        <span className="font-serif text-2xl">{product.name.split(" ")[0]}</span>
      </div>
      <div className="flex flex-1 flex-col gap-2 p-4">
        <div className="flex items-start justify-between gap-3">
          <h2 className="font-medium leading-tight">{product.name}</h2>
          <StockBadge label={product.stock_label} />
        </div>
        <p className="text-sm text-stone-500">{product.category_name}</p>
        <div className="mt-auto flex items-center justify-between pt-2">
          <span className="font-medium">{money(product.price_cents)}</span>
          <span className="text-sm text-stone-500">{product.rating.toFixed(1)} / 5</span>
        </div>
      </div>
    </Link>
  );
}
