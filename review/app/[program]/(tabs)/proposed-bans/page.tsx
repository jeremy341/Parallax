import { QueuePage, type QueuePageProps } from "@/components/queue/QueuePage";

export const metadata = { title: "Proposed bans" };

export default function Page(props: QueuePageProps) {
  return <QueuePage {...props} id="proposed-bans" show="ban_proposed" />;
}
