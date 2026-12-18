# Design: <Change Name>

## Technical Approach

<!-- High-level strategy. 2-4 sentences on the approach. -->

## Stack

<!-- Technologies, frameworks, libraries used or introduced in this change. -->

| Layer | Technology | Reason |
|---|---|---|
| <!-- e.g., GPU compute --> | <!-- e.g., wgpu/WGSL --> | <!-- e.g., Cross-platform Vulkan/Metal abstraction --> |

## Architecture Decisions

### Decision: <Decision title>

<Description of the decision and why it was made.>

**Alternatives considered:**
- <Alternative 1>: <Why rejected>
- <Alternative 2>: <Why rejected>

### Decision: <Decision title>

<Description of the decision and why it was made.>

## Data Flow

<!-- How data moves through the system. Use a diagram or numbered steps. -->

```
<Component A>
       │
       ▼
<Component B> ◄──► <Data Store>
       │
       ▼
<Component C>
```

## Crate/Module Changes

<!-- Files created, modified, deleted. Group by crate. -->

### `mobile-core`
- `src/pipeline/stack/new_module.rs` (new)
- `src/pipeline/mod.rs` (modified)

### `mobile-gpu`
- `src/shaders/stack/new_shader.wgsl` (new)

## Platform Impact

<!-- How this change affects each platform. -->

| Platform | Impact |
|---|---|
| Android | <!-- e.g., New JNI bridge method required --> |
| iOS | <!-- e.g., New C ABI function required --> |
| Shared | <!-- e.g., New core module, no platform changes --> |

## Alternatives Considered

<!-- Other approaches and why they were rejected. -->

### Alternative: <Name>
<Description>. Rejected because: <reason>.

## Open Questions

<!-- Genuinely deferrable unknowns. Resolve before tasks if they would change
     the specs, approach, or task breakdown. Omit if none. -->

- [ ] <Question> — deferred because <reason>
