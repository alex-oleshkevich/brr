<script lang="ts">
  import { SECTION_FIELDS } from '$lib/settings/fields';
  import SectionForm from '$lib/settings/SectionForm.svelte';

  let { data } = $props();
</script>

{#key data.section.id}
  <SectionForm section={data.section} def={SECTION_FIELDS[data.section.id]} />
{/key}
