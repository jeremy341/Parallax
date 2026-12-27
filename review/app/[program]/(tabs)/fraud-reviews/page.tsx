import { QueuePage, type QueuePageProps } from "@/components/queue/QueuePage";

export const metadata = { title: "Fraud reviews" };

export default function Page(props: QueuePageProps) {
  return <QueuePage {...props} id="fraud-reviews" show="fraud" />;
}
