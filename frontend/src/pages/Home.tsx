import { Search } from "lucide-react";
import { useEffect, useState } from "react";
import { useCategories, useProducts } from "../api/hooks";
import { ProductCard } from "../components/ProductCard";

export function Home() {
  const categories = useCategories();
  const [category, setCategory] = useState("");
  const [search, setSearch] = useState("");
  const [debounced, setDebounced] = useState("");

  useEffect(() => {
    const timer = setTimeout(() => setDebounced(search.trim()), 300);
    return () => clearTimeout(timer);
  }, [search]);

  const products = useProducts(debounced, category);

  return (
    <div>
      <section className="overflow-hidden rounded-3xl bg-stone-900 px-6 py-10 text-white sm:px-10">
        <p className="text-sm uppercase tracking-[0.2em] text-amber-200">Everyday goods</p>
        <h1 className="mt-2 max-w-xl font-serif text-4xl leading-tight sm:text-5xl">
          Tools, clothes, and things for the house.
        </h1>
        <p className="mt-3 max-w-lg text-stone-300">
          Prices, ratings, and live stock from the catalog and inventory services.
        </p>
      </section>

      <div className="mt-6 flex flex-col gap-3 sm:flex-row sm:items-center">
        <label className="relative flex-1">
          <Search className="absolute left-3 top-2.5 text-stone-400" size={16} />
          <input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search products"
            className="w-full rounded-full border border-stone-300 bg-white py-2 pl-9 pr-4"
          />
        </label>
        <div className="flex gap-2 overflow-auto">
          <button
            className={`rounded-full px-3 py-1.5 text-sm ${category === "" ? "bg-stone-900 text-white" : "bg-white ring-1 ring-stone-200"}`}
            onClick={() => setCategory("")}
          >
            All
          </button>
          {categories.data?.map((item) => (
            <button
              key={item.id}
              className={`rounded-full px-3 py-1.5 text-sm whitespace-nowrap ${category === item.slug ? "bg-stone-900 text-white" : "bg-white ring-1 ring-stone-200"}`}
              onClick={() => setCategory(item.slug)}
            >
              {item.name}
            </button>
          ))}
        </div>
      </div>

      {products.isLoading && <p className="mt-8 text-stone-500">Loading products…</p>}
      {products.isError && <p className="mt-8 text-rose-700">{products.error.message}</p>}
      {products.data && products.data.items.length === 0 && (
        <p className="mt-8 text-stone-500">No products match that search.</p>
      )}
      <div className="mt-6 grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {products.data?.items.map((product) => (
          <ProductCard key={product.id} product={product} />
        ))}
      </div>
    </div>
  );
}
