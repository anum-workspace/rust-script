# RustScript Native UI

## Goal

Let developers use JSX, component composition, React-inspired state, and Tailwind-style styling to build native applications without a mandatory browser DOM or JavaScript UI runtime.

## UI Source

RustScript UI source files are planned to use the `.rsx` extension, distinguishing them from general `.rss` modules and React's `.jsx` files. `.rsx` parsing and compilation are not implemented yet.

Example design syntax:

```rsx
// App.rsx
function App() {
    const [count, setCount] = useState(0);

    return (
        <Window title="RustScript">
            <Column className="p-6 gap-4">
                <Text className="text-2xl font-bold">
                    Count: {count}
                </Text>
                <Button onClick={() => setCount(count + 1)}>
                    Increment
                </Button>
            </Column>
        </Window>
    );
}
```

This example expresses the intended developer experience. It is not evidence that these components or hooks are already implemented.

## Compilation Model

The compiler should transform JSX and component declarations into a native component tree and associated operations:
- Component creation
- Properties
- Layout constraints
- Style values
- Event handlers
- State dependencies
- Native rendering instructions

Do not compile JSX into a browser DOM by default.

## Component System

Components should be:
- Composable
- Reusable
- Type-checkable
- Efficient to update
- Accessible
- Suitable for native rendering

React-inspired syntax may be adopted, but implementation should be designed for RustScript semantics and native execution rather than copying React internals blindly.

## State and Updates

The state system should support:
- Local component state
- Event-driven updates
- Dependency tracking
- Predictable lifecycle
- Efficient reconciliation
- Safe state storage

Define hook ordering, component identity, update batching, and error behavior explicitly.

## Layout

The native layout system should progressively support:
- Flexbox-inspired layouts
- Grid-inspired layouts
- Intrinsic sizing
- Spacing and padding
- Alignment
- Responsive constraints
- Overflow
- Text measurement

The implementation may use a mature layout engine if its behavior, licensing, and integration fit the project.

## Styling

Support a defined subset of CSS concepts and Tailwind-style utility classes.

Compile styles into native representations where possible. The final app should not require a browser CSS engine.

Potential initial style features:
- Colors
- Backgrounds
- Spacing
- Width and height
- Flex layout
- Typography
- Borders
- Radius
- Shadows
- Alignment
- States
- Transitions

## Rendering Backend

Keep rendering, windowing, layout, input, accessibility, and platform integration modular.

Evaluate technologies based on:
- Portability
- Performance
- Maintenance
- Licensing
- Native capability
- Accessibility
- Ecosystem maturity

Avoid coupling language syntax directly to one rendering backend.

## Accessibility

Native UI should provide a path to:
- Keyboard navigation
- Screen-reader semantics
- Focus management
- Accessible names and roles
- Platform accessibility integration

Accessibility must be considered in the component model, not added as an afterthought.
