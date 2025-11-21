package main

type RiskCriteriaValue struct {
	Value  string `json:"value"`
	Points int    `json:"points"`
}

type RiskFactor struct {
	Name          string              `json:"name"`
	WeightPercent int                 `json:"weight_percent"`
	Criteria      []RiskCriteriaValue `json:"criteria"`
}

type RiskCategory struct {
	Category      string       `json:"category"`
	WeightPercent int          `json:"weight_percent"`
	Factors       []RiskFactor `json:"factors"`
	Note          string       `json:"note,omitempty"`
}
