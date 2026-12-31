"use server";

import type { Api } from "../api";
import { run } from "./run";

export async function saveAddresses(...args: Parameters<Api["saveAddresses"]>) {
  return run((api) => api.saveAddresses(...args));
}
export async function saveSubmitForm(...args: Parameters<Api["saveSubmitForm"]>) {
  return run((api) => api.saveSubmitForm(...args));
}
export async function newSecret(...args: Parameters<Api["newSecret"]>) {
  return run((api) => api.newSecret(...args));
}
export async function newKey(...args: Parameters<Api["newKey"]>) {
  return run((api) => api.newKey(...args));
}
export async function revokeKey(...args: Parameters<Api["revokeKey"]>) {
  return run((api) => api.revokeKey(...args));
}
export async function newWebhook(...args: Parameters<Api["newWebhook"]>) {
  return run((api) => api.newWebhook(...args));
}
export async function deleteWebhook(...args: Parameters<Api["deleteWebhook"]>) {
  return run((api) => api.deleteWebhook(...args));
}
export async function testWebhook(...args: Parameters<Api["testWebhook"]>) {
  return run((api) => api.testWebhook(...args));
}
export async function resendDelivery(...args: Parameters<Api["resendDelivery"]>) {
  return run((api) => api.resendDelivery(...args));
}
