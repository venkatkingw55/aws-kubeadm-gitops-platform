import { Route, Routes } from "react-router-dom";
import { AuthModal } from "./components/AuthModal";
import { CartDrawer } from "./components/CartDrawer";
import { Header } from "./components/Header";
import { Checkout } from "./pages/Checkout";
import { Home } from "./pages/Home";
import { Orders } from "./pages/Orders";
import { ProductPage } from "./pages/Product";

export function App() {
  return (
    <div className="min-h-screen">
      <Header />
      <main className="mx-auto max-w-6xl px-4 py-6">
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/products/:id" element={<ProductPage />} />
          <Route path="/checkout" element={<Checkout />} />
          <Route path="/orders" element={<Orders />} />
        </Routes>
      </main>
      <CartDrawer />
      <AuthModal />
    </div>
  );
}
