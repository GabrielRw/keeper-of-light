import { createFileRoute } from "@tanstack/react-router";
import { FileTextIcon, LockIcon, NotebookPenIcon } from "lucide-react";

import { librarySources, memories } from "@/data/placeholder";
import { Badge } from "@/components/ui/badge";
import { Card, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Button } from "@/components/ui/button";

export const Route = createFileRoute("/_shell/library")({ component: Library });

function Library() {
  return (
    <div className="mx-auto max-w-4xl p-6">
      <Tabs defaultValue="sources">
        <TabsList>
          <TabsTrigger value="sources">Sources</TabsTrigger>
          <TabsTrigger value="memories">Memories</TabsTrigger>
        </TabsList>
        <TabsContent value="sources" className="mt-4 grid gap-3 sm:grid-cols-2">
          {librarySources.map((s) => (
            <Card key={s.id}>
              <CardHeader>
                <CardTitle className="flex items-center gap-2 text-sm">
                  {s.kind === "File" ? <FileTextIcon className="size-4" /> : <NotebookPenIcon className="size-4" />}
                  {s.title}
                </CardTitle>
                <CardDescription className="flex items-center gap-2">
                  {s.kind} · {s.items} items
                  <Badge variant="outline" className="gap-1 text-[10px]">
                    <LockIcon className="size-2.5" /> {s.scope}
                  </Badge>
                </CardDescription>
              </CardHeader>
            </Card>
          ))}
        </TabsContent>
        <TabsContent value="memories" className="mt-4 flex flex-col gap-3">
          {memories.map((m) => (
            <Card key={m.id}>
              <CardHeader className="flex flex-row items-start justify-between gap-4">
                <div className="space-y-1">
                  <CardTitle className="text-sm font-normal">{m.claim}</CardTitle>
                  <CardDescription>{m.evidence} pieces of evidence</CardDescription>
                </div>
                <div className="flex items-center gap-2">
                  <Badge variant={m.status === "Approved" ? "default" : "secondary"}>{m.status}</Badge>
                  {m.status === "Candidate" && <Button size="sm" variant="outline">Review</Button>}
                </div>
              </CardHeader>
            </Card>
          ))}
        </TabsContent>
      </Tabs>
    </div>
  );
}
