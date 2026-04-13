const expenses = [];

const expenseNameInput = document.getElementById("expenseName");
const amountInput = document.getElementById("amount");
const categoryInput = document.getElementById("category");
const addExpenseBtn = document.getElementById("addExpenseBtn");
const autoCategorizeBtn = document.getElementById("autoCategorizeBtn");
const filterCategory = document.getElementById("filterCategory");
const expenseList = document.getElementById("expenseList");
const expenseChartCanvas = document.getElementById("expenseChart");
const totalSpent = document.getElementById("totalSpent");

const analyzeBtn = document.getElementById("analyzeBtn");
const aiTopCategory = document.getElementById("aiTopCategory");
const aiSummary = document.getElementById("aiSummary");
const aiTip = document.getElementById("aiTip");

let expenseChart = null;
if (window.ChartDataLabels) {
  Chart.register(ChartDataLabels);
}

async function loadExpenses() {
  try {
    const response = await fetch("/expenses");

    if (!response.ok) {
      throw new Error("Failed to load expenses");
    }

    const data = await response.json();

    expenses.length = 0;
    expenses.push(...data);

    renderExpenses();
  } catch (error) {
    console.error("Error loading expenses:", error);
  }
}

async function autoCategorizeExpense() {
  const name = expenseNameInput.value.trim();

  if (!name) {
    alert("Enter an expense name first.");
    return;
  }

  try {
    const response = await fetch("/categorize", {
      method: "POST",
      headers: {
        "Content-Type": "application/json"
      },
      body: JSON.stringify({ name })
    });

    const text = await response.text();

    if (!response.ok) {
      alert(`Categorize failed: ${response.status} ${text}`);
      return;
    }

    const data = JSON.parse(text);
    categoryInput.value = data.category;
  } catch (error) {
    console.error("Error categorizing expense:", error);
    alert(`Could not auto-categorize expense: ${error.message}`);
  }
}

async function analyzeSpending() {
  try {
    const response = await fetch("/ai-summary");
    const text = await response.text();

    if (!response.ok) {
      alert(`AI summary failed: ${response.status} ${text}`);
      return;
    }

    const data = JSON.parse(text);

    aiTopCategory.innerHTML = `<strong>Top Category:</strong> ${data.top_category}`;
    aiSummary.textContent = `Summary: ${data.summary}`;
    aiTip.textContent = `Tip: ${data.tip}`;
  } catch (error) {
    console.error("Error analyzing spending:", error);
  }
}

async function addExpense() {
  const name = expenseNameInput.value.trim();
  const amount = parseFloat(amountInput.value);
  const category = categoryInput.value;

  if (!name || isNaN(amount) || !category) {
    alert("Please fill out all fields.");
    return;
  }

  const newExpense = { name, amount, category };

  try {
    const response = await fetch("/expenses", {
      method: "POST",
      headers: {
        "Content-Type": "application/json"
      },
      body: JSON.stringify(newExpense)
    });

    if (!response.ok) {
      throw new Error("Failed to save expense");
    }

    const savedExpense = await response.json();

    expenses.unshift(savedExpense);

    expenseNameInput.value = "";
    amountInput.value = "";
    categoryInput.value = "";

    renderExpenses();
  } catch (error) {
    console.error("Error saving expense:", error);
    alert("Could not save expense.");
  }
}

async function deleteExpense(id) {
  try {
    const response = await fetch(`/expenses/${id}`, {
      method: "DELETE"
    });

    const text = await response.text();

    if (!response.ok) {
      alert(`Delete failed: ${response.status} ${text}`);
      return;
    }

    const index = expenses.findIndex(exp => Number(exp.id) === Number(id));
    if (index !== -1) {
      expenses.splice(index, 1);
    }

    renderExpenses();
  } catch (error) {
    console.error("Error deleting expense:", error);
    alert(`Delete error: ${error.message}`);
  }
}

function renderExpenses() {
  expenseList.innerHTML = "";

  const selectedCategory = filterCategory.value;

  const filteredExpenses =
    selectedCategory === "All"
      ? expenses
      : expenses.filter(exp => exp.category === selectedCategory);

  filteredExpenses.forEach(expense => {
    const li = document.createElement("li");

    const textSpan = document.createElement("span");
    textSpan.textContent =
      `${expense.name} - $${Number(expense.amount).toFixed(2)} (${expense.category})`;

    const deleteBtn = document.createElement("button");
    deleteBtn.type = "button";
    deleteBtn.className = "delete-btn";
    deleteBtn.textContent = "Delete";

    deleteBtn.addEventListener("click", () => {
      deleteExpense(expense.id);
    });

    li.appendChild(textSpan);
    li.appendChild(deleteBtn);

    expenseList.appendChild(li);
  });

  const total = expenses.reduce((sum, exp) => sum + Number(exp.amount), 0);
  if (totalSpent) {
    totalSpent.textContent = `Total: $${total.toFixed(2)}`;
  }

  updateChart();
}



function updateChart() {
  if (!expenseChartCanvas) return;

  const categoryTotals = {
    Food: 0,
    Bills: 0,
    Transportation: 0,
    Leisure: 0,
    Savings: 0
  };

  expenses.forEach(exp => {
    if (categoryTotals.hasOwnProperty(exp.category)) {
      categoryTotals[exp.category] += Number(exp.amount);
    }
  });

  const labels = Object.keys(categoryTotals);
  const data = Object.values(categoryTotals);

  const ctx = expenseChartCanvas.getContext("2d");

  if (expenseChart) {
    expenseChart.destroy();
  }

  expenseChart = new Chart(ctx, {
    type: "pie",
    data: {
      labels,
      datasets: [
        {
          label: "Spending by Category",
          data: data
        }
      ]
    },
    options: {
      responsive: true,
      plugins: {
        legend: {
          position: "bottom"
        },
        tooltip: {
          callbacks: {
            label: function(context) {
              const value = Number(context.raw || 0);
              const total = context.dataset.data.reduce((a, b) => a + b, 0);
              const percentage = total ? ((value / total) * 100).toFixed(1) : "0.0";
              return `${context.label}: $${value.toFixed(2)} (${percentage}%)`;
            }
          }
        },
        datalabels: {
          formatter: (value, context) => {
            const total = context.chart.data.datasets[0].data.reduce((a, b) => a + b, 0);
            const percentage = total ? ((value / total) * 100).toFixed(1) : "0.0";
            return `${percentage}%`;
          },
          color: "#fff",
          font: {
            weight: "bold",
            size: 14
          }
        }
      }
    }
  });
}

if (addExpenseBtn) {
  addExpenseBtn.addEventListener("click", addExpense);
}

if (autoCategorizeBtn) {
  autoCategorizeBtn.addEventListener("click", autoCategorizeExpense);
}

if (filterCategory) {
  filterCategory.addEventListener("change", renderExpenses);
}

if (analyzeBtn) {
  analyzeBtn.addEventListener("click", analyzeSpending);
}

loadExpenses();