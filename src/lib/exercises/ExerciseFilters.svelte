<script lang="ts">
  import { AREAS } from "../body/artwork";
  import SearchField from "../ui/SearchField.svelte";
  import Select from "../ui/Select.svelte";
  import { capitalize, DIFFICULTIES, EQUIPMENT, TYPES } from "./exercises";
  import type { Filters } from "./filters.svelte";

  let { filters }: { filters: Filters } = $props();

  const options = (any: string, values: readonly string[]) => [
    { value: "", label: any },
    ...values.map((value) => ({ value, label: capitalize(value) }))
  ];
</script>

<div class="flex flex-col gap-2">
  <SearchField label="Search exercises" bind:value={filters.search} />
  <div class="grid grid-cols-2 gap-2">
    <Select label="Muscle" items={options("Any muscle", AREAS)} bind:value={filters.area} />
    <Select label="Equipment" items={options("Any equipment", EQUIPMENT)} bind:value={filters.equipment} />
    <Select label="Difficulty" items={options("Any difficulty", DIFFICULTIES)} bind:value={filters.difficulty} />
    <Select label="Type" items={options("Any type", TYPES)} bind:value={filters.type} />
  </div>
</div>
