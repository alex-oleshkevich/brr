<script lang="ts">
  import ActivityPanel from '$lib/runs/ActivityPanel.svelte';
  import RetentionNote from '$lib/runs/RetentionNote.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
</script>

<PageHeader title="Events" description="Everything brr did: launches, tabs, logins, captchas, installs and settings changes." />
<RetentionNote />
<ActivityPanel />
