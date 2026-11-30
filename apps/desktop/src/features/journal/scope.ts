import type { PrivacyScopeDto } from "@/lib/ipc/bindings";

/** Display names for privacy scopes (PRODUCT_SPEC.md §6). */
export const scopeLabel: Record<PrivacyScopeDto, string> = {
  private_only: "Private Only",
  personal_agent: "Personal Agent",
  professional: "Professional",
  public_content_approved: "Public-Content Approved",
};

export const scopeHelp: Record<PrivacyScopeDto, string> = {
  private_only: "Only for your private reflection. Never used in drafts or shared output.",
  personal_agent: "Your personal agent may use this in conversations with you.",
  professional: "May be used for work-related writing. Not automatically public.",
  public_content_approved: "May appear in drafts meant for publishing.",
};
