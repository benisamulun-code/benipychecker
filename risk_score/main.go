package main

import (
	"encoding/json"
	"fmt"
	"os"
)

func main() {
	fileContent, err := os.ReadFile("risk_criteria.json")
	if err != nil {
		panic(err)
	}

	var categories []RiskCategory
	if err := json.Unmarshal(fileContent, &categories); err != nil {
		panic(err)
	}

	fmt.Printf("Successfully loaded %d risk categories.\n", len(categories))
	for _, cat := range categories {
		fmt.Printf("Category: %s (Weight: %d%%)\n", cat.Category, cat.WeightPercent)
		for _, factor := range cat.Factors {
			fmt.Printf("  Factor: %s (Weight: %d%%)\n", factor.Name, factor.WeightPercent)
			for _, crit := range factor.Criteria {
				fmt.Printf("    - %s: %d points\n", crit.Value, crit.Points)
			}
		}
	}
}
