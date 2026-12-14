<script lang="ts">
  import AgentCallsPanel from '$lib/runs/AgentCallsPanel.svelte';
  import RetentionNote from '$lib/runs/RetentionNote.svelte';
  import PageHeader from '$lib/ui/PageHeader.svelte';
</script>

<PageHeader title="Agent calls" description="Every MCP tool call an agent made, with its arguments, result and timing." />
<RetentionNote calls />
<AgentCallsPanel />
