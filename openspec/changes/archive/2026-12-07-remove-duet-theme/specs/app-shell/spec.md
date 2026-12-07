## MODIFIED Requirements

### Requirement: Colours of a band
The band of a permission request and of a question SHALL have the bar and the icon in the role `attention`, on `attention_background`. Amber is then the colour of a request only.
The band of each other dialog SHALL have the bar in the role `border_focus`, on `canvas_background`, and SHALL have no icon.

#### Scenario: Colours of a request band
- **WHEN** a custom theme sets `attention = "#ffb02e"` and `attention_background = "#201a10"`, and a question of the agent opens
- **THEN** the bar of the band has the colour `#ffb02e`
- **AND** the cells of the band have the background `#201a10`
