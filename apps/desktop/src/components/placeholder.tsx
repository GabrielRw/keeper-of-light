import { Icon, type IconSvgElement } from "@/components/icon";
import { Button } from "@/components/ui/button";

export function Placeholder({ icon, title, text }: { icon: IconSvgElement; title: string; text: string }) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-3 p-6 text-center">
      <div className="flex size-12 items-center justify-center rounded-xl bg-muted">
        <Icon icon={icon} className="size-6 text-muted-foreground" />
      </div>
      <h2 className="text-lg font-semibold">{title}</h2>
      <p className="max-w-sm text-sm text-muted-foreground">{text}</p>
      <Button variant="outline" size="sm" disabled>
        Coming later
      </Button>
    </div>
  );
}
