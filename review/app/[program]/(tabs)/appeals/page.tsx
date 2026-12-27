import { QueuePage, type QueuePageProps } from "@/components/queue/QueuePage";

export const metadata = { title: "Appeals" };

export default function Page(props: QueuePageProps) {
  return <QueuePage {...props} id="appeals" show="appeal" />;
}
