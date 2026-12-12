<script lang="ts">
  let { class: klass = "" }: { class?: string } = $props();
</script>

<!-- Brand/Swoosh dari FigCraft (node 152), bayangan 12/4 blur 4. -->
<svg class={klass} viewBox="0 0 696 550" fill="none" aria-hidden="true">
  <defs>
    <filter id="swoosh-shadow" x="-5%" y="-5%" width="115%" height="115%">
      <feDropShadow dx="12" dy="4" stdDeviation="2" flood-color="#000" flood-opacity="0.25" />
    </filter>
  </defs>
  <path
    filter="url(#swoosh-shadow)"
    fill="#FF3030"
    d="M61.912 196.489C61.912 196.489 276.416 5.177 286.186 13.279C295.957 21.381 220.484 168.06 220.484 168.06C220.484 168.06 500.984 -17.045 516.778 1.276C530.677 13.279 310.825 262.192 310.825 262.192C310.825 262.192 682.931 136.235 679.772 163.637C693.67 189.539 68.23 542.06 68.23 542.06L0 271.036L61.912 196.489Z"
  />
</svg>
