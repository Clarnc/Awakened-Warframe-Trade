import { useEffect, useMemo, useRef, useState } from "react";

export interface TraitSelectOption {
  value: string;
  label: string;
}

interface UseTraitSelectControllerArgs {
  value: string;
  options: TraitSelectOption[];
  onChange: (value: string) => void;
}

/** Pure TypeScript controller for the in-DOM searchable TraitSelect dropdown. */
export function useTraitSelectController({
  value,
  options,
  onChange,
}: UseTraitSelectControllerArgs) {
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState("");
  const containerRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const selectedLabel = useMemo(() => {
    return options.find((o) => o.value === value)?.label ?? options[0]?.label ?? "";
  }, [options, value]);

  const filteredOptions = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return options;
    return options.filter((o) => o.label.toLowerCase().includes(q));
  }, [options, filter]);

  useEffect(() => {
    if (!open) {
      setFilter("");
      return;
    }
    requestAnimationFrame(() => inputRef.current?.focus());

    const onMouseDown = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };

    document.addEventListener("mousedown", onMouseDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onMouseDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  const handleSelect = (nextValue: string) => {
    onChange(nextValue);
    setOpen(false);
  };

  return {
    open,
    toggleOpen: () => setOpen((v) => !v),
    filter,
    setFilter,
    selectedLabel,
    filteredOptions,
    containerRef,
    inputRef,
    handleSelect,
  };
}
