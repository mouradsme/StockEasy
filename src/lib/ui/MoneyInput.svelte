<script lang="ts">
  import FixedInput from './FixedInput.svelte';
  import type { FixedInputProps } from './fixed';
  let { value = $bindable(0), decimals = 2, ...props }: FixedInputProps = $props();
</script>

<FixedInput {...props} bind:value {decimals} />