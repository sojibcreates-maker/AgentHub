import { english } from "./locales/en";

export type AppLanguage = "en";

const LANGUAGE_STORAGE_KEY = "maam_language";
const translations: Readonly<Record<string, string>> = english;

function loadLanguage(): AppLanguage {
  try {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, "en");
  } catch {
  }
  return "en";
}

let language: AppLanguage = loadLanguage();
document.documentElement.lang = "en";
document.title = "AgentHub";

export function getLanguage(): AppLanguage {
  return language;
}

export function setLanguage(_next: AppLanguage): void {
  language = "en";
  document.documentElement.lang = "en";
  document.title = "AgentHub";
  try {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, "en");
  } catch {
  }
}

export function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

type MessageValue = string | number | boolean | null | undefined;

function interpolate(message: string, values: MessageValue[]): string {
  if (values.length === 0) return message;
  return message.replace(/\{(\d+)\}/g, (placeholder, index) =>
    Number(index) < values.length ? String(values[Number(index)]) : placeholder
  );
}

export function t(source: string, ...values: MessageValue[]): string {
  const message = Object.hasOwn(translations, source) ? translations[source] : source;
  return interpolate(message, values);
}

export function tHtml(source: string, ...values: MessageValue[]): string {
  const message = Object.hasOwn(translations, source) ? escapeHtml(translations[source]) : escapeHtml(source);
  return interpolate(message, values);
}

export function tBackend(source: string): string {
  if (!source) return source;
  const trimmed = source.trim();
  if (Object.hasOwn(translations, trimmed)) {
    return translations[trimmed];
  }
  return source;
}

export function tError(err: unknown): string {
  return tBackend(String(err));
}
