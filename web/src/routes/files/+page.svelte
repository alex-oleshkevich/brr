<script lang="ts">
  import ArtifactList from '$lib/runs/ArtifactList.svelte';
  import RetentionNote from '$lib/runs/RetentionNote.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
</script>

<PageHeader title="Files" description="Screenshots, PDFs, recordings and downloads that browsers saved." />
<RetentionNote />
<ArtifactList />
