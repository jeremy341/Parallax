import { QueuePage, type QueuePageProps } from "@/components/queue/QueuePage";

export const metadata = { title: "Reviewed" };

export default function Page(props: QueuePageProps) {
  return <QueuePage {...props} id="reviewed" show="done" />;
}
