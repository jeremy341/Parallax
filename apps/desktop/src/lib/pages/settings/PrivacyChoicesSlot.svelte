<script lang="ts">
  import { PrivacyChoices } from '$lib/privacy';
</script>

<div class="set-privacy-choices">
  <PrivacyChoices />
</div>

<style>
  .set-privacy-choices {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
</style>
