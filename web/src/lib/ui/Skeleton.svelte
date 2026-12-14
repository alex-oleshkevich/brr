<script lang="ts">
  let {
    width = '100%',
    height = '12px',
    radius = 'var(--radius-sm)',
  }: { width?: string; height?: string; radius?: string } = $props();
</script>

<span class="skeleton" aria-hidden="true" style:width style:height style:border-radius={radius}></span>

<style>
  /* Hidden for the first 150 ms so a fast load never flashes a placeholder. */
  .skeleton {
    display: block;
    background: var(--surface-sunken);
    opacity: 0;
    animation:
      appear 1ms linear 150ms forwards,
      pulse 1.4s ease-in-out 150ms infinite alternate;
  }

  @keyframes appear {
    to {
      opacity: 0.6;
    }
  }

  @keyframes pulse {
    from {
      opacity: 0.6;
    }
    to {
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .skeleton {
      animation: appear 1ms linear 150ms forwards;
    }
  }
</style>
