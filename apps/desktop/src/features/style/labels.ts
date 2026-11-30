import type { AuthorshipDto, StyleLabelDto } from "@/lib/ipc/bindings";

/** Context labels (PRODUCT_SPEC.md §2.2). A label says where writing comes from. */
export const LABEL_TEXT: Record<StyleLabelDto, string> = {
  text_messages: "Text messages",
  conversations: "Conversations",
  essays: "Essays",
  professional: "Professional",
  social: "Social",
  other: "Other",
};

export const LABELS = Object.keys(LABEL_TEXT) as StyleLabelDto[];

/** Who wrote a sample, in the owner's words. */
export const AUTHORSHIP_TEXT: Record<AuthorshipDto, string> = {
  user: "Me",
  third_party: "Someone else",
  ai_generated: "AI",
  unknown: "Not sure",
};

export const AUTHORSHIPS = Object.keys(AUTHORSHIP_TEXT) as AuthorshipDto[];
