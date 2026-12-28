import Link from "next/link";
import { EmptyState, buttonClass } from "@/components/ui";

export default function NotFound() {
  return (
    <main className="py-24">
      <EmptyState title="Not found">This page is not there, or it is not yours to see.</EmptyState>
      <p className="text-center"><Link className={buttonClass("outline")} href="/">Your programs</Link></p>
    </main>
  );
}
