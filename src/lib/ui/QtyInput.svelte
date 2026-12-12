<script lang="ts">
  import FixedInput from './FixedInput.svelte';
  import type { FixedInputProps } from './fixed';
  let { value = $bindable(1000), ...props }: Omit<FixedInputProps, 'decimals'> = $props();
</script>

<FixedInput {...props} bind:value decimals={3} trim />