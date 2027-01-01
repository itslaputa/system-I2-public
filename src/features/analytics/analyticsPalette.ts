export type RootCategoryColor = {
  backgroundColor: string;
  borderColor: string;
};

export const ROOT_CATEGORY_ORDER = [
  "Деньги",
  "Здоровье",
  "Логика",
  "Психика",
  "Отношения",
  "Рутина",
  "Система",
] as const;

export const ROOT_CATEGORY_COLORS: Record<string, RootCategoryColor> = {
  Деньги: {
    backgroundColor: "#c2b4ff",
    borderColor: "#c2b4ff",
  },
  Здоровье: {
    backgroundColor: "#7395f1",
    borderColor: "#7395f1",
  },
  Логика: {
    backgroundColor: "#9390ff",
    borderColor: "#9390ff",
  },
  Психика: {
    backgroundColor: "#bb88d8",
    borderColor: "#bb88d8",
  },
  Отношения: {
    backgroundColor: "#e195ae",
    borderColor: "#e195ae",
  },
  Рутина: {
    backgroundColor: "#6577c9",
    borderColor: "#6577c9",
  },
  Система: {
    backgroundColor: "#99afcf",
    borderColor: "#99afcf",
  },
};

export const FALLBACK_ROOT_CATEGORY_COLOR: RootCategoryColor = {
  backgroundColor: "rgba(173, 184, 199, 0.88)",
  borderColor: "rgba(138, 150, 166, 0.96)",
};

export function normalizeRootCategoryLabel(label: string) {
  const normalizedKey = label
    .trim()
    .replace(/[.!?]+$/u, "")
    .toLowerCase();

  switch (normalizedKey) {
    case "деньги":
      return "Деньги";
    case "здоровье":
      return "Здоровье";
    case "логика":
      return "Логика";
    case "психика":
      return "Психика";
    case "отношения":
      return "Отношения";
    case "рутина":
      return "Рутина";
    case "система":
      return "Система";
    default:
      return label.trim().replace(/[.!?]+$/u, "");
  }
}

export function getRootCategoryColor(label: string): RootCategoryColor {
  return (
    ROOT_CATEGORY_COLORS[normalizeRootCategoryLabel(label)] ??
    FALLBACK_ROOT_CATEGORY_COLOR
  );
}
