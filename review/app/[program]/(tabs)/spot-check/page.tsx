import { QueuePage, type QueuePageProps } from "@/components/queue/QueuePage";

export const metadata = { title: "Spot check" };

export default function Page(props: QueuePageProps) {
  return <QueuePage {...props} id="spot-check" show="second_look" />;
}
