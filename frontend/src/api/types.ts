export type Category = {
  id: string;
  slug: string;
  name: string;
};

export type Product = {
  id: string;
  category_id: string;
  category_slug: string;
  category_name: string;
  name: string;
  description: string;
  price_cents: number;
  rating: number;
  specs: Record<string, string>;
  stock: number;
  stock_label: "In Stock" | "Low Stock" | "Out of Stock" | string;
};

export type ProductPage = {
  items: Product[];
  page: number;
  limit: number;
  total: number;
};

export type CartItem = {
  product_id: string;
  name: string;
  qty: number;
  unit_price_cents: number;
};

export type Cart = {
  items: CartItem[];
  subtotal_cents: number;
};

export type User = {
  id: string;
  email: string;
};

export type AuthResponse = {
  access_token: string;
  refresh_token: string;
  expires_in: number;
  user: User;
};

export type ShippingAddress = {
  full_name: string;
  line1: string;
  city: string;
  postal_code: string;
  country: string;
};

export type OrderStatus = "PENDING" | "CONFIRMED" | "FAILED" | "SHIPPED";

export type OrderItem = {
  product_id: string;
  name: string;
  qty: number;
  unit_price_cents: number;
};

export type Order = {
  id: string;
  user_id: string;
  status: OrderStatus;
  subtotal_cents: number;
  card_last4: string;
  shipping: ShippingAddress;
  items: OrderItem[];
  created_at: string;
};
